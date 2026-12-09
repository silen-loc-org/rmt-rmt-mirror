class Outer(val base: Int) {
    inner class In(val k: Int) {
        fun value(): Int = k + base
    }
    fun all(): Array<In> = arrayOf(In(1))
    fun pair(): Pair<In, Int> = Pair(In(2), 3)
    fun nested(): List<List<In>> = listOf(listOf(In(4)))
    fun star(): List<*> = listOf(In(5))
    val many: MutableList<In> = mutableListOf()
}
fun main() {
    val o = Outer(1)
    println(o.all()[0].value())
    println(o.pair().first.value())
    println(o.nested()[0][0].value())
    println(o.star().size)
    o.many.add(o.In(7))
    println(o.many[0].value())
}
