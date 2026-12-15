class E(override val key: String) : MutableMap.MutableEntry<String, Int> {
    override var value: Int = 3
    override fun setValue(newValue: Int): Int {
        val old = value
        value = newValue
        return old
    }
}

interface Box<T> {
    var item: T
}

class IntBox : Box<Int> {
    override var item: Int = 10
}

class LBox(override var item: Long) : Box<Long>

fun main() {
    val e = E("k")
    println(e.key)
    println(e.value)
    println(e.setValue(8))
    println(e.value + 1)
    val m: MutableMap.MutableEntry<String, Int> = e
    println(m.setValue(20) + m.value)
    val b = IntBox()
    b.item = 5
    println(b.item + 1)
    val g: Box<Int> = b
    g.item = 9
    println(g.item * 2)
    val l = LBox(4L)
    val gl: Box<Long> = l
    gl.item = 7L
    println(gl.item + 1L)
}
