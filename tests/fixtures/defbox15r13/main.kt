data class Src(val address: String, val port: Int? = 0, val scheme: String? = null)

fun f(p: Int? = 0, q: Long? = 5L): String = "$p $q"

fun main(args: Array<String>) {
    println(Src("a"))
    println(Src("b", null, "s").port)
    println(f())
}
