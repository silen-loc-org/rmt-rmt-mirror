fun main() {
    val f = {
        val q by lazy { 7 }
        q
    }
    val g = {
        val s by lazy { "text" }
        s + "!"
    }
    println(f())
    println(g())
}
