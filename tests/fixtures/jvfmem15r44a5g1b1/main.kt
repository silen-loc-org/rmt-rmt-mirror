class C(@JvmField val id: Int) {
    @JvmField var limit = 3
    fun show() = id + limit
    fun grow() { limit = limit + 1 }
}

fun main() {
    val c = C(7)
    println(c.id)
    c.limit = 5
    println(c.limit)
    c.limit++
    c.limit += 2
    println(c.show())
    c.grow()
    println(c.limit)
}
