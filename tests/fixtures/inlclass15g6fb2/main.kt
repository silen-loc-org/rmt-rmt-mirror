package p

fun interface Get<A, B> {
    fun run(a: A, b: String): B
}

inline fun inlSam(crossinline fn: (String) -> String): Get<String, String> = Get { _, s -> fn(s) }

fun useSam(): String = inlSam { it + "y" }.run("", "b")
