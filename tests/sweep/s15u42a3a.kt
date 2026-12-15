// Local functions of generic classes and functions: the class or function type parameters that a local's
// signature mentions (captured values, parameters, result) are the local's own type parameters in its Signature.
class Bst<T : Comparable<T>> {
    private class Node<T>(val value: T) {
        var left: Node<T>? = null
        var right: Node<T>? = null
    }

    private var root: Node<T>? = null

    fun insert(v: T) {
        val r = root
        if (r == null) root = Node(v) else root = r
    }

    fun inOrder(): List<T> {
        val out = ArrayList<T>()
        fun walk(n: Node<T>?) {
            if (n == null) return
            walk(n.left)
            out.add(n.value)
            walk(n.right)
        }
        walk(root)
        return out
    }

    fun height(): Int {
        fun h(n: Node<T>?): Int = if (n == null) 0 else 1 + maxOf(h(n.left), h(n.right))
        return h(root)
    }

    fun sameAs(v: T): Boolean {
        fun eq(x: T, y: Int): Boolean = x == v && y > 0
        return eq(v, 1)
    }
}

class Pair2<A, B> {
    fun swapped(a: A, b: B): Int {
        fun pick(y: B, x: A): Int = 1
        fun plain(x: Int): Int = x + 1
        return pick(b, a) + plain(2)
    }
    fun captured(a: A): Int {
        val k = 5
        fun g(x: A): Int = k
        return g(a)
    }
}

fun <T> generic(v: T): String {
    fun show(x: T): String = x.toString()
    fun unrelated(x: Int): Int = x * 2
    return show(v) + unrelated(2)
}

fun main() {
    val tree = Bst<Int>()
    tree.insert(4)
    println(tree.inOrder())
    println(tree.height())
    println(tree.sameAs(4))
    println(Pair2<String, Int>().swapped("a", 3))
    println(Pair2<String, Int>().captured("b"))
    println(generic(7))
}
