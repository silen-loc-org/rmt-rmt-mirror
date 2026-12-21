@JvmField val top = 5
@JvmField var count = 1

class R {
    fun total() = top + count
}

class C(@JvmField val id: Int) {
    @JvmField var limit = 3
    fun show() = id + limit
    fun grow() { limit = limit + 1 }
}

object O {
    @JvmField val x = "a"
    @JvmField var n = 1
    fun bump() { n = n + 1 }
    fun show() = x
}

fun make(): C = C(4)

fun main() {
    println(top)
    count = 6
    count++
    println(++count)
    println(R().total())
    val c = C(7)
    println(c.id)
    c.limit = 5
    c.limit++
    c.limit += 2
    println(c.show())
    make().limit++
    println(make().limit)
    c.grow()
    println(c.limit)
    println(O.x)
    println(O.show())
    O.n = 2
    O.bump()
    O.n++
    println(++O.n)
    O.n += 2
    println(O.n)
}
