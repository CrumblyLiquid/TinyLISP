(defun null (x)
    (eq x nil)
)

(defun length (x)
    (if (null x)
        0
        (+ 1 (length (cdr x)))
    )
)

(length '(1 2 (5 6)))

(defun not (x)
    (if x nil t)
)
