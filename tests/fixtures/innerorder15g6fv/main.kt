package p

interface Box {
    fun get(): Int
}

fun open(box: Box): Int = box.get()

inline fun make(x: Int): Int = open(object : Box {
    override fun get() = 1
}) + x

inline fun make(x: Int, y: Int): Int = open(object : Box {
    override fun get() = 2
}) + x + y

fun main() {
    println(make(3))
}
