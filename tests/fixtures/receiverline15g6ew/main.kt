package p

class A(private val t: String) {
    private val r = t.replace(
        "a",
        "b"
    ).toRegex()

    fun f(s: String) = s.replace(
        "a",
        "b"
    ).toRegex()
}
