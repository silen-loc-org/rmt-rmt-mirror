// A `for` over a source Iterator that inherits `hasNext` and `next` from its open superclasses: kotlinc calls the
// inherited `next` on the loop value's own class (`invokevirtual Sub.next`), and writes no `remove` stub in the subclass.
open class Base : Iterator<Int> {
    var n = 0
    override fun hasNext() = n < 3
    override fun next(): Int = n++
}

open class Mid : Base()

class Sub : Mid()

class Half : Base() {
    override fun hasNext() = n < 2
}

fun main() {
    for (i in Sub()) println(i)
    for (i in Half()) println(i)
}
