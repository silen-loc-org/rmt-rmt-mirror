interface Source {
    fun lengthy(): Int
    fun pick(x: String?): String?
}

fun make(captured: String): Source = object : Source {
    override fun lengthy(): Int = synchronized(this) { captured.length }

    override fun pick(x: String?): String? = x?.takeIf { it.length > captured.length }
}

fun main() {
    val s = make("ab")
    println(s.lengthy())
    println(s.pick("abc"))
    println(s.pick("a"))
}
