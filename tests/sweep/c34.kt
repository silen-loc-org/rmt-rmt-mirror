// Tree algorithms on a binary search tree: recursive insert and traversal, nullable children, and an inner iterator class.
class Bst<T : Comparable<T>> {
    private class Node<T>(val value: T) {
        var left: Node<T>? = null
        var right: Node<T>? = null
    }

    private var root: Node<T>? = null
    var size: Int = 0
        private set

    fun insert(v: T): Boolean {
        val r = root
        if (r == null) {
            root = Node(v)
            size++
            return true
        }
        var cur: Node<T> = r
        while (true) {
            val c = v.compareTo(cur.value)
            if (c == 0) return false
            val next = if (c < 0) cur.left else cur.right
            if (next == null) {
                if (c < 0) cur.left = Node(v) else cur.right = Node(v)
                size++
                return true
            }
            cur = next
        }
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

    fun min(): T? {
        var cur = root ?: return null
        while (true) cur = cur.left ?: return cur.value
    }

    fun contains(v: T): Boolean {
        var cur = root
        while (cur != null) {
            val c = v.compareTo(cur.value)
            if (c == 0) return true
            cur = if (c < 0) cur.left else cur.right
        }
        return false
    }

    inner class Cursor : Iterator<T> {
        private val pending = ArrayDeque<T>().apply { addAll(inOrder()) }
        override fun hasNext(): Boolean = pending.isNotEmpty()
        override fun next(): T = pending.removeFirst()
        fun remaining(): Int = pending.size
    }
}

fun main() {
    val tree = Bst<Int>()
    val keys = listOf(50, 30, 70, 20, 40, 60, 80, 30, 65)
    val fresh = keys.map { tree.insert(it) }
    println(fresh)
    println(tree.inOrder())
    println("size=${tree.size} height=${tree.height()} min=${tree.min()}")
    println(listOf(65, 66, 20).map { tree.contains(it) })

    val cursor = tree.Cursor()
    val firstTwo = listOf(cursor.next(), cursor.next())
    println(firstTwo)
    println("remaining=${cursor.remaining()}")
    println(cursor.asSequence().filter { it % 20 == 0 }.toList())

    val words = Bst<String>()
    for (w in "the quick brown fox jumps over the lazy dog".split(' ')) words.insert(w)
    println(words.inOrder())
    println(words.size)
    println(words.height())
    println(words.min())

    val empty = Bst<Double>()
    println(empty.min())
    println(empty.inOrder().isEmpty())
    println(empty.height())
    val doubles = Bst<Double>().apply {
        listOf(2.5, -1.0, 0.0).forEach { insert(it) }
    }
    println(doubles.inOrder())
    println(doubles.Cursor().asSequence().map { it * 2 }.toList())
}
