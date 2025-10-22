const usernameInput = document.querySelector('.input');
const searchError = document.getElementById('searchError');
const modal = document.getElementById('successModal');
const modalImage = modal.querySelector('.modalImage');
const closeModalButton = modal.querySelector('.modalClose');
const printButton = modal.querySelector('.modalAction');
const searchIcon = document.querySelector('.searchIcon');
let errorClearTimerId;

const lookupUser = async (username) => {
  const trimmed = username.trim();
  if (!trimmed) {
    throw { message: 'Enter a username to continue.' };
  }

  const encoded = encodeURIComponent(trimmed);
  let response;
  try {
    response = await fetch(`/${encoded}`);
  } catch (error) {
    throw { message: 'Something went wrong.' };
  }

  if (response.status === 404) {
    throw { message: 'We could not find that user. Try another one.' };
  }

  if (!response.ok) {
    throw { message: 'Something went wrong.' };
  }

  const imageSrc = await response.url;

  return { imageSrc };
};

const startLookupLoading = () => {
  if (searchIcon) {
    searchIcon.classList.add('is-loading');
  }
  usernameInput.setAttribute('aria-busy', 'true');
  usernameInput.setAttribute('disabled', 'true');
};

const stopLookupLoading = () => {
  if (searchIcon) {
    searchIcon.classList.remove('is-loading');
  }
  usernameInput.removeAttribute('aria-busy');
  usernameInput.removeAttribute('disabled');
};

const preloadImage = (imageSrc) =>
  new Promise((resolve, reject) => {
    const testImage = new Image();
    testImage.onload = () => resolve(imageSrc);
    testImage.onerror = () =>
      reject({ message: 'We could not load the sticker image. Try again.' });
    testImage.src = imageSrc;
  });

const openModal = (imageSrc) => {
  modalImage.src = imageSrc;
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
  const target = imageSrc || '/static/images/sticker.svg';
  const url = new URL('/static/sticker.html', window.location.href);
  url.searchParams.set('image', target);
  window.open(url.toString(), '_blank', 'noopener');
};

usernameInput.addEventListener('keydown', (event) => {
  if (event.key !== 'Enter') {
    return;
  }
  event.preventDefault();
  if (searchIcon && searchIcon.classList.contains('is-loading')) {
    return;
  }
  clearError();
  startLookupLoading();
  lookupUser(usernameInput.value)
    .then((data) => preloadImage(data.imageSrc))
    .then((imageSrc) => {
      stopLookupLoading();
      openModal(imageSrc);
    })
    .catch((error) => {
      stopLookupLoading();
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
