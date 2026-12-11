use std::sync::{Arc, Mutex, PoisonError};

type Callback<T> = Box<dyn FnMut(T) + Send>;

pub(crate) struct SharedCallback<T> {
    callback: Arc<Mutex<Callback<T>>>,
}

impl<T> Clone for SharedCallback<T> {
    fn clone(&self) -> Self {
        Self {
            callback: Arc::clone(&self.callback),
        }
    }
}

impl<T> SharedCallback<T> {
    pub(crate) fn new(callback: Callback<T>) -> Self {
        Self {
            callback: Arc::new(Mutex::new(callback)),
        }
    }

    pub(crate) fn call(&self, value: T) {
        let mut callback = self.callback.lock().unwrap_or_else(PoisonError::into_inner);
        callback(value);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::channel;

    use super::SharedCallback;

    #[test]
    fn forwards_values_from_every_clone_in_order() {
        let (sender, receiver) = channel();
        let callback = SharedCallback::new(Box::new(move |value: u8| sender.send(value).unwrap()));
        let clone = callback.clone();
        callback.call(1);
        clone.call(2);
        callback.call(3);
        drop((callback, clone));
        assert_eq!(receiver.iter().collect::<Vec<_>>(), [1, 2, 3]);
    }
}
