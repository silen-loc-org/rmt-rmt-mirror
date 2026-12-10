// An inner class of a generic class (row 15u38u): `this$0` is `LOuter<TU;>;`, the constructor has the `Signature`
// without the outer instance, and the inner class is built through its outer instance. The outer's type parameters
// are not read by the inner class here (the refusals of the other shapes name their rows: 15u38u2 to 15u38u7).
class Outer<U>(val base: U) {
    inner class In(val k: Int) {
        fun show(): String = "$k"
    }

    fun count(): Int {
        val inner = In(3)
        return inner.k + 1
    }
}

class Pair2<A, B>(val first: A, val second: B) {
    inner class Side(val tag: Int) {
        fun label(): String = "side$tag"
        fun <R> wrap(x: R): List<R> = listOf(x)
    }

    fun side(): Int {
        val s = Side(7)
        return s.tag + s.label().length
    }
}

class Cov<out T>(val seed: Int) {
    inner class Step(val n: Int) {
        fun next(): Int = n + seed
    }

    fun run(): Int = Step(2).next()
}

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

class Tree<T>(private val root: String, private var size: Int) {
    private inner class Walker {
        fun visit(): String = root + size
        fun bump() {
            size++
        }
    }

    fun walk(): String {
        val w = Walker()
        w.bump()
        return w.visit()
    }
}

fun main() {
    val o = Outer("s")
    println(o.count())
    println(o.base)
    println(o.In(4).show())
    println(Pair2("a", 1).side())
    println(Cov<String>(5).run())
    println(Pair2(1, 2).Side(9).tag)
    val h = Holder<Int>("ab")
    println(h.start())
    println(h.Node(4).label())
    println(Tree<String>("r", 2).walk())
}
