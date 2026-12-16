fun main() {
    val d = ArrayList<Double>()
    listOf<Any>(1, "s", 2.0).filterIsInstanceTo(d)
    println(d)
    val e = ArrayList<String>()
    listOf<Any>(1, "s", 2.0).filterIsInstanceTo(e)
    println(e)
    val f = mutableListOf<Int>()
    listOf<Any>(1, "s", 2.0).filterIsInstanceTo(f)
    println(f)
    val g: MutableList<Any> = ArrayList()
    listOf<Any>(1, "s", 2.0).filterIsInstanceTo(g)
    println(g)
}
