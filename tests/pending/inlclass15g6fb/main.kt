package p

fun interface Get<A, B> {
    fun run(a: A, b: String): B
}

inline fun inl(crossinline fn: (String) -> String): (String) -> String = { s -> fn(s) }

inline fun inlSam(crossinline fn: (String) -> String): Get<String, String> = Get { _, s -> fn(s) }

fun plain(fn: (String) -> String): Get<String, String> = Get { _, s -> fn(s) }

fun useIt(): String = inl { it + "x" }("a") + inlSam { it + "y" }.run("", "b") + plain { it }.run("", "c")
