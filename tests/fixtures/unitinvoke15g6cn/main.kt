package p

fun interface EF : ((String) -> Unit) -> ((String) -> Unit)

fun then(self: EF, next: (String) -> Unit): (String) -> Unit = { s: String -> self(next)(s) }

fun f1(next: (String) -> Unit): (String) -> Unit = { s: String -> next(s) }

fun f2(self: EF): (String) -> Unit = { s: String -> self(f1({ })) }
