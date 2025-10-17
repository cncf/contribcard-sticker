const usernameInput = document.querySelector('.input');
const searchError = document.getElementById('searchError');
const modal = document.getElementById('successModal');
const modalImage = modal.querySelector('.modalImage');
const closeModalButton = modal.querySelector('.modalClose');
const printButton = modal.querySelector('.modalAction');
let errorClearTimerId;

const mockLookupUser = (username) =>
  new Promise((resolve, reject) => {
    const trimmed = username.trim();
    window.clearTimeout(mockLookupUser.timer);
    mockLookupUser.timer = window.setTimeout(() => {
      if (!trimmed) {
        reject({ message: 'Enter a username to continue.' });
        return;
      }
      if (trimmed.toLowerCase() === 'fail') {
        reject({ message: 'We could not find that user. Try another one.' });
        return;
      }
      resolve({ imageSrc: './public/images/sticker.svg' });
    }, 250);
  });

const openModal = (data) => {
  modalImage.src = data.imageSrc;
  modal.classList.add('is-visible');
  modal.setAttribute('aria-hidden', 'false');
  usernameInput.value = '';
};

const closeModal = () => {
  modal.classList.remove('is-visible');
  modal.setAttribute('aria-hidden', 'true');
};

const showError = (message) => {
  window.clearTimeout(errorClearTimerId);
  searchError.textContent = message;
  searchError.classList.add('is-visible');
  usernameInput.value = '';
  document.activeElement.blur();
  errorClearTimerId = window.setTimeout(() => {
    clearError();
  }, 10000);
};

const clearError = () => {
  window.clearTimeout(errorClearTimerId);
  errorClearTimerId = undefined;
  searchError.textContent = '';
  searchError.classList.remove('is-visible');
};

const printSticker = (imageSrc) => {
  const target = imageSrc || './public/images/sticker.svg';
  const url = new URL('./sticker.html', window.location.href);
  url.searchParams.set('image', target);
  window.open(url.toString(), '_blank', 'noopener');
};

usernameInput.addEventListener('keydown', (event) => {
  if (event.key !== 'Enter') {
    return;
  }
  event.preventDefault();
  clearError();
  mockLookupUser(usernameInput.value)
    .then((data) => {
      openModal(data);
    })
    .catch((error) => {
      showError(error && error.message ? error.message : 'Something went wrong.');
    });
});

usernameInput.addEventListener('focus', () => {
  clearError();
});

closeModalButton.addEventListener('click', closeModal);

modal.addEventListener('click', (event) => {
  if (event.target === modal) {
    closeModal();
  }
});

document.addEventListener('keydown', (event) => {
  if (event.key === 'Escape' && modal.classList.contains('is-visible')) {
    closeModal();
  }
});

printButton.addEventListener('click', () => {
  closeModal();
  printSticker(modalImage.src);
});
