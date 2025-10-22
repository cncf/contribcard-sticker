const usernameInput = document.querySelector('.input');
const searchError = document.getElementById('searchError');
const modal = document.getElementById('successModal');
const modalImage = modal.querySelector('.modalImage');
const closeModalButton = modal.querySelector('.modalClose');
const printButton = modal.querySelector('.modalActionPrint');
const saveButton = modal.querySelector('.modalActionSave');
const searchButton = document.querySelector('.searchButton');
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
  if (searchButton) {
    searchButton.setAttribute('disabled', 'true');
    searchButton.setAttribute('aria-busy', 'true');
  }
};

const stopLookupLoading = () => {
  if (searchIcon) {
    searchIcon.classList.remove('is-loading');
  }
  usernameInput.removeAttribute('aria-busy');
  usernameInput.removeAttribute('disabled');
  if (searchButton) {
    searchButton.removeAttribute('aria-busy');
    searchButton.removeAttribute('disabled');
  }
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

const printSticker = () => {
  window.print();
};

const saveSticker = async (imageSrc) => {
  const target = imageSrc || '/static/images/sticker.svg';
  let response;
  try {
    response = await fetch(target);
  } catch (error) {
    throw { message: 'We could not save the sticker. Try again.' };
  }

  if (!response.ok) {
    throw { message: 'We could not save the sticker. Try again.' };
  }

  const blob = await response.blob();
  const downloadUrl = window.URL.createObjectURL(blob);
  const url = new URL(target, window.location.href);
  const filename =
    url.pathname.split('/').filter(Boolean).pop() || 'contribcard-sticker.svg';
  const anchor = document.createElement('a');
  anchor.href = downloadUrl;
  anchor.download = filename;
  document.body.appendChild(anchor);
  anchor.click();
  anchor.remove();
  window.URL.revokeObjectURL(downloadUrl);
};

const performLookup = () => {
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
};

usernameInput.addEventListener('keydown', (event) => {
  if (event.key !== 'Enter') {
    return;
  }
  event.preventDefault();
  performLookup();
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

if (printButton) {
  printButton.addEventListener('click', () => {
    printSticker();
  });
}

if (saveButton) {
  saveButton.addEventListener('click', () => {
    saveSticker(modalImage.src).catch((error) => {
      showError(error && error.message ? error.message : 'Something went wrong.');
    });
  });
}

if (searchButton) {
  searchButton.addEventListener('click', () => {
    performLookup();
  });
}
