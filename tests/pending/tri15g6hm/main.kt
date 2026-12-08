class C {
    fun e(s: String?): Boolean? = s?.isEmpty()
    fun g(s: String?): Boolean = s?.isEmpty() ?: false
}

fun main() {
    println(C().e("a"))
}
