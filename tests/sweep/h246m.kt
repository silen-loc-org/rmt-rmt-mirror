sealed class Tree<T : Comparable<T>> {
    class Leaf<T : Comparable<T>> : Tree<T>()

    class Node<T : Comparable<T>>(val left: Tree<T>, val value: T, val right: Tree<T>) : Tree<T>()
}

fun <T : Comparable<T>> Tree<T>.insert(x: T): Tree<T> = when (this) {
    is Tree.Leaf<T> -> Tree.Node(Tree.Leaf(), x, Tree.Leaf())
    is Tree.Node<T> -> when {
        x < value -> Tree.Node(left.insert(x), value, right)
        x > value -> Tree.Node(left, value, right.insert(x))
        else -> this
    }
}

fun <T : Comparable<T>> Tree<T>.inorder(): List<T> = when (this) {
    is Tree.Leaf<T> -> emptyList()
    is Tree.Node<T> -> left.inorder() + value + right.inorder()
}

fun <T : Comparable<T>> Tree<T>.depth(): Int = when (this) {
    is Tree.Leaf<T> -> 0
    is Tree.Node<T> -> 1 + maxOf(left.depth(), right.depth())
}

fun <T : Comparable<T>> Tree<T>.contains(x: T): Boolean = when (this) {
    is Tree.Leaf<T> -> false
    is Tree.Node<T> -> when {
        x < value -> left.contains(x)
        x > value -> right.contains(x)
        else -> true
    }
}

inline fun <reified R> List<Any?>.filterIs(): List<R> = filterIsInstance<R>()

class Cache<K : Any, V : Any>(private val loader: (K) -> V) {
    private val store = LinkedHashMap<K, V>()

    var misses = 0
        private set

    fun get(k: K): V = store.getOrPut(k) {
        misses++
        loader(k)
    }

    fun keys(): List<K> = store.keys.toList()
}

fun <T, R : Comparable<R>> List<T>.maxByKey(key: (T) -> R): T? {
    var best: T? = null
    var bestKey: R? = null
    for (x in this) {
        val k = key(x)
        if (bestKey == null || k > bestKey) {
            best = x
            bestKey = k
        }
    }
    return best
}

fun main() {
    val t0: Tree<Int> = Tree.Leaf()
    var t = t0
    for (x in listOf(5, 3, 8, 1, 4, 7, 9, 3)) t = t.insert(x)
    println(t.inorder())
    println(t.depth())
    println(listOf(4, 6, 9).map { t.contains(it) })

    val start: Tree<String> = Tree.Leaf()
    val words = listOf("m", "c", "x", "a").fold(start) { acc, w -> acc.insert(w) }
    println(words.inorder())
    println(words.depth())
    println(Tree.Leaf<Int>().inorder())

    val cache = Cache<Int, String> { k -> "v${k * k}" }
    println(cache.get(3))
    println(cache.get(3))
    println(cache.get(-2))
    println("${cache.misses} ${cache.keys()}")

    val mixed: List<Any?> = listOf(1, "two", 3.0, null, "five", 6)
    println(mixed.filterIs<String>())
    println(mixed.filterIs<Int>().sum())
    println(mixed.filterIs<Double>())

    println(listOf("pear", "fig", "banana").maxByKey { it.length })
    println(emptyList<Int>().maxByKey { it })
    println(listOf(3, -10, 7).maxByKey { -it * it })
}
