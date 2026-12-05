package p

class A(private val t: String) {
    private val r = t.replace(
        "a",
        "b"
    ).toRegex()

    private val q = rep(t, { x ->
        x
    }, { y ->
        y
    }).toRegex()

    private fun rep(s: String, f: (String) -> String, g: (String) -> String): String = s

    fun f(s: String) = s.replace(
        "a",
        "b"
    ).toRegex()
}
