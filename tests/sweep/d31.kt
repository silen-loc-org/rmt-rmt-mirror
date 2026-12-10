// A generic binary search tree with Comparable keys, traversal into lists and a value-class key.
@JvmInline
value class Priority(val level: Int) : Comparable<Priority> {
    override fun compareTo(other: Priority): Int = level.compareTo(other.level)
}

class Tree<K : Comparable<K>, V> {
    private class Node<K, V>(val key: K, var value: V, var left: Node<K, V>? = null, var right: Node<K, V>? = null)

    private var root: Node<K, V>? = null
    var size = 0
        private set

    fun put(key: K, value: V) {
        root = insert(root, key, value)
    }

    private fun insert(node: Node<K, V>?, key: K, value: V): Node<K, V> {
        if (node == null) {
            size++
            return Node(key, value)
        }
        when {
            key < node.key -> node.left = insert(node.left, key, value)
            key > node.key -> node.right = insert(node.right, key, value)
            else -> node.value = value
        }
        return node
    }

    fun get(key: K): V? {
        var cur = root
        while (cur != null) {
            cur = when {
                key < cur.key -> cur.left
                key > cur.key -> cur.right
                else -> return cur.value
            }
        }
        return null
    }

    fun inOrder(): List<Pair<K, V>> {
        val out = ArrayList<Pair<K, V>>()
        fun walk(n: Node<K, V>?) {
            if (n == null) return
            walk(n.left)
            out.add(n.key to n.value)
            walk(n.right)
        }
        walk(root)
        return out
    }

    fun height(): Int {
        fun h(n: Node<K, V>?): Int = if (n == null) 0 else 1 + maxOf(h(n.left), h(n.right))
        return h(root)
    }
}

fun main() {
    val t = Tree<Int, String>()
    for (k in listOf(50, 30, 70, 20, 40, 60, 80, 30)) t.put(k, "v$k")
    println(t.size)
    println(t.inOrder())
    println(t.get(40))
    println(t.get(45))
    println(t.height())

    val words = Tree<String, Int>()
    for ((i, w) in "delta alpha charlie bravo".split(' ').withIndex()) words.put(w, i)
    println(words.inOrder())
    println(words.get("charlie"))
    println(words.get("zulu"))

    val byPriority = Tree<Priority, List<String>>()
    byPriority.put(Priority(3), listOf("ship"))
    byPriority.put(Priority(1), listOf("fix"))
    byPriority.put(Priority(3), listOf("ship", "test"))
    println(byPriority.size)
    println(byPriority.inOrder())
    println(byPriority.get(Priority(3)))
    println(byPriority.get(Priority(2)))

    val chars = Tree<Char, Boolean>()
    "tree".forEach { chars.put(it, it in "aeiou") }
    println(chars.inOrder())
    println(chars.height())

    val longs = Tree<Long, Double?>()
    longs.put(5L, null)
    longs.put(-5L, 0.5)
    println(longs.inOrder())
    println(longs.get(5L))
    println(longs.get(-5L))

    val nested = Tree<Int, Tree<String, Int>>()
    val inner = Tree<String, Int>()
    inner.put("x", 1)
    nested.put(1, inner)
    println(nested.get(1)?.inOrder())
    println(nested.get(2)?.size)

    val empty = Tree<Int, Int>()
    println(empty.inOrder())
    println(empty.height())
    println(empty.get(0))
    val pairsTree = Tree<Priority, Char>()
    pairsTree.put(Priority(2), 'b')
    pairsTree.put(Priority(1), 'a')
    println(pairsTree.inOrder())
}
