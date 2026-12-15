interface Box<T> {
    var item: T
}

class IntBox : Box<Int> {
    override var item: Int = 0
}

class SBox : Box<String> {
    override var item: String = "s"
}

class LBox(override var item: Long) : Box<Long>

class NBox : Box<Int?> {
    override var item: Int? = null
}

fun main() {
    val b = IntBox()
    b.item = 5
    println(b.item + 1)
    val g: Box<Int> = b
    g.item = 9
    println(g.item * 2)
    val s = SBox()
    s.item = "t"
    println(s.item)
    val l = LBox(4L)
    val gl: Box<Long> = l
    gl.item = 7L
    println(gl.item)
    val n = NBox()
    val h: Box<Int?> = n
    h.item = 3
    println(h.item)
}
