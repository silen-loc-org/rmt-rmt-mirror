// An inner class of a generic class (row 15u38u): `this$0` is `LOuter<TU;>;`, the constructor's `Signature`
// leaves out the outer instance, and the inner class is built through its outer instance and read through its methods.
class Holder<T>(val item: String) {
    inner class Node(val depth: Int) {
        fun label(): String = item + depth
        fun deeper(): Int = depth + 1
    }

    fun start(): Int {
        val n = Node(0)
        return n.deeper() + n.label().length
    }
}

class Stack<E>(private val tag: String) {
    inner class Frame(val level: Int) {
        fun describe(): String = tag + level
    }

    fun top(): String = Frame(2).describe()
}

fun main() {
    val h = Holder<Int>("ab")
    println(h.start())
    println(h.Node(4).label())
    println(h.Node(4).deeper())
    println(Stack<String>("s").top())
}
