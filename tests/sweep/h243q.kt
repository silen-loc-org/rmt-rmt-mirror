interface Visitor<R> {
    fun visitLeaf(v: Int): R
    fun visitNode(l: Tree, r: Tree): R
}

sealed class Tree {
    abstract fun <R> accept(v: Visitor<R>): R
}

class Leaf(val value: Int) : Tree() {
    override fun <R> accept(v: Visitor<R>): R = v.visitLeaf(value)
}

class Branch(val left: Tree, val right: Tree) : Tree() {
    override fun <R> accept(v: Visitor<R>): R = v.visitNode(left, right)
}

object SumVisitor : Visitor<Int> {
    override fun visitLeaf(v: Int): Int = v
    override fun visitNode(l: Tree, r: Tree): Int = l.accept(this) + r.accept(this)
}

class DepthVisitor : Visitor<Int> {
    override fun visitLeaf(v: Int): Int = 0
    override fun visitNode(l: Tree, r: Tree): Int = 1 + maxOf(l.accept(this), r.accept(this))
}

class ShowVisitor : Visitor<String> {
    override fun visitLeaf(v: Int): String = v.toString()
    override fun visitNode(l: Tree, r: Tree): String = "(${l.accept(this)} ${r.accept(this)})"
}

fun build(lo: Int, hi: Int): Tree =
    if (lo == hi) Leaf(lo) else {
        val mid = (lo + hi) / 2
        Branch(build(lo, mid), build(mid + 1, hi))
    }

fun mapLeaves(t: Tree, f: (Int) -> Int): Tree = when (t) {
    is Leaf -> Leaf(f(t.value))
    is Branch -> Branch(mapLeaves(t.left, f), mapLeaves(t.right, f))
}

fun leavesOf(t: Tree): List<Int> {
    val out = mutableListOf<Int>()
    fun walk(n: Tree) {
        when (n) {
            is Leaf -> out += n.value
            is Branch -> {
                walk(n.left)
                walk(n.right)
            }
        }
    }
    walk(t)
    return out
}

class Cache<K, V : Any>(private val loader: (K) -> V) {
    private val map = HashMap<K, V>()
    var misses = 0
        private set

    fun get(key: K): V = map.getOrPut(key) {
        misses++
        loader(key)
    }
}

fun main() {
    val t = build(1, 5)
    println(t.accept(SumVisitor))
    println(t.accept(DepthVisitor()))
    println(t.accept(ShowVisitor()))
    val doubled = mapLeaves(t) { it * 2 }
    println(doubled.accept(SumVisitor))
    println(leavesOf(doubled))
    println(leavesOf(build(7, 7)))

    val squares = Cache<Int, Long> { k -> k.toLong() * k }
    println(squares.get(12) + squares.get(3) + squares.get(12))
    println("misses=${squares.misses}")

    val strLen = Cache<String, Int> { it.length }
    println((listOf("aa", "bbb", "aa").sumOf { strLen.get(it) }))
    println(strLen.misses)

    val visitors: List<Visitor<*>> = listOf(SumVisitor, DepthVisitor(), ShowVisitor())
    for (v in visitors) {
        val r = t.accept(v)
        println("${v::class.simpleName}: $r")
    }
}
