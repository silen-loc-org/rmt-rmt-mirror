// A class whose `private val` is an `Array<Any?>`: its field descriptor is written in the metadata, as
// `Array` is not the class the descriptor names (`ClassMapperLite` maps `kotlin/Array` to nothing).
class Stack<T>(capacity: Int) {
    private val items = arrayOfNulls<Any?>(capacity)
    private var size = 0

    fun push(x: T): Boolean {
        if (size == items.size) return false
        items[size++] = x
        return true
    }

    fun peekAll(): List<T> = (size - 1 downTo 0).map { items[it] as T }
}

fun main() {
    val s = Stack<String>(3)
    println(s.push("a") && s.push("b"))
    println(s.peekAll())
}
