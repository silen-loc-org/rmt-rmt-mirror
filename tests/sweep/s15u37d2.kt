// Local classes with no captured local: no constructor parameters and no members, a local class whose
// constructor is called in a lambda that the function returns, a recursive local class with a nullable
// self-typed property, a cast to the local class, and a local class in a `sumOf` pipeline.
fun marker(): Int {
    class Empty
    return Empty().hashCode() * 0 + 7
}

fun factory(base: Int): () -> Int {
    class Step(val by: Int) {
        fun next(v: Int): Int = v + by
    }
    val step = Step(base)
    return { step.next(10) }
}

fun chain(k: Int): Int {
    class Node(val v: Int, val next: Node?) {
        fun total(): Int = v + (next?.total() ?: 0)
    }
    return Node(k, Node(1, null)).total()
}

fun cast(k: Int): Int {
    class T(val n: Int)
    val a: Any = T(k)
    val t = a as T
    return t.n + (if (t == a) 10 else 0)
}

fun sum(k: Int): Int {
    class T(val n: Int)
    val xs = listOf(T(1), T(k))
    return xs.sumOf { it.n }
}

fun main() {
    println(marker())
    println(factory(5)())
    println(chain(3))
    println(cast(3))
    println(sum(3))
}
