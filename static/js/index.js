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
let lastContributor = '';

// Fetch the sticker image URL for a given username.
const searchContributor = async (username) => {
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
    throw { message: 'We could not find the first commit for the user provided.' };
  }

  if (!response.ok) {
    throw { message: 'Something went wrong.' };
  }

  lastContributor = trimmed;
  const imageSrc = await response.url;

  return { imageSrc };
};

// Disable inputs and show spinner while a search request is in flight.
const startSearchLoading = () => {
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

// Restore input interactivity after the search request completes.
const endSearchLoading = () => {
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

// Ensure the sticker image loads before showing the modal.
const preloadImage = (imageSrc, username) =>
  new Promise((resolve, reject) => {
    const testImage = new Image();
    testImage.dataset.username = username;
    testImage.onload = () => resolve(imageSrc);
    testImage.onerror = () =>
      reject({ message: 'We could not load the sticker image. Try again.' });
    testImage.src = imageSrc;
  });

// Display the success modal with the contributor sticker.
const openModal = (imageSrc) => {
  modalImage.src = imageSrc;
  if (lastContributor && lastContributor.length > 0) {
    modalImage.dataset.username = lastContributor;
  } else {
    delete modalImage.dataset.username;
  }
  modal.classList.add('is-visible');
  modal.setAttribute('aria-hidden', 'false');
};

// Hide the success modal when user dismisses it.
const closeModal = () => {
  usernameInput.value = '';
  modal.classList.remove('is-visible');
  modal.setAttribute('aria-hidden', 'true');
};

// Surface an error message to users and auto-clear it after a delay.
const showError = (message) => {
  window.clearTimeout(errorClearTimerId);
  searchError.textContent = message;
  searchError.classList.add('is-visible');
  document.activeElement.blur();
  errorClearTimerId = window.setTimeout(() => {
    clearError();
  }, 10000);
};

// Remove any visible error messaging and cancel pending timers.
const clearError = () => {
  window.clearTimeout(errorClearTimerId);
  errorClearTimerId = undefined;
  searchError.textContent = '';
  searchError.classList.remove('is-visible');
};

// Trigger the print dialog for the current page.
const printSticker = () => {
  window.print();
};

// Download the sticker image.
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
  const dataUsername = modalImage.dataset.username;
  const filename = `${dataUsername && dataUsername.length > 0 ? dataUsername : 'contribcard-sticker'}.png`;
  const anchor = document.createElement('a');
  anchor.href = downloadUrl;
  anchor.download = filename;
  document.body.appendChild(anchor);
  anchor.click();
  anchor.remove();
  window.URL.revokeObjectURL(downloadUrl);
};

// Coordinate the full search workflow and handle success or failure.
const startSearch = () => {
  if (searchIcon && searchIcon.classList.contains('is-loading')) {
    return;
  }
  clearError();
  startSearchLoading();
  searchContributor(usernameInput.value)
    .then((data) => preloadImage(data.imageSrc, usernameInput.value))
    .then((imageSrc) => {
      endSearchLoading();
      openModal(imageSrc);
    })
    .catch((error) => {
      endSearchLoading();
      showError(error && error.message ? error.message : 'Something went wrong.');
    });
};

usernameInput.addEventListener('keydown', (event) => {
  if (event.key !== 'Enter') {
    return;
  }
  event.preventDefault();
  startSearch();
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
    startSearch();
  });
}
