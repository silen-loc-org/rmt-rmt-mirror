import kotlin.concurrent.atomics.AtomicInt
import kotlin.concurrent.atomics.AtomicIntArray
import kotlin.concurrent.atomics.AtomicLong
import kotlin.concurrent.atomics.AtomicLongArray
import kotlin.concurrent.atomics.ExperimentalAtomicApi
import kotlin.concurrent.atomics.fetchAndUpdate
import kotlin.concurrent.atomics.fetchAndUpdateAt
import kotlin.concurrent.atomics.updateAndFetch
import kotlin.concurrent.atomics.updateAndFetchAt

@OptIn(ExperimentalAtomicApi::class)
fun bump(c: AtomicInt, step: Int): Int {
    val v = c.updateAndFetch {
        val d = step * 2
        if (d > 4) it + d else it - d
    }
    return v + 1
}

@OptIn(ExperimentalAtomicApi::class)
fun main() {
    val a = AtomicInt(5)
    val r = a.updateAndFetch { it + 1 }
    println(r)
    val f = a.fetchAndUpdate { it * 3 }
    println(f)
    println(a.load())
    val k = 7
    val g = a.updateAndFetch { if (it > k) it - k else it + k }
    println(g)
    println(bump(a, 3))
    println(a.load())
    for (i in 0 until 3) {
        val old = a.fetchAndUpdate { x -> x + i }
        println("$i $old")
    }
    println("v=${a.updateAndFetch { it * 2 }}")
    val l = AtomicLong(5L)
    println(l.updateAndFetch { it + 1L })
    println(l.fetchAndUpdate { it * 3L })
    val s = l.updateAndFetch { x ->
        val y = x / 2L
        y + 1L
    }
    println(s)
    val arr = AtomicIntArray(intArrayOf(1, 2, 3))
    println(arr.updateAndFetchAt(1) { it + 10 })
    println(arr.fetchAndUpdateAt(2) { x -> x - 1 })
    println(arr.loadAt(2))
    val init = LongArray(2) { it.toLong() }
    val la = AtomicLongArray(init)
    println(la.updateAndFetchAt(1) { it + 4L })
    println(la.fetchAndUpdateAt(0) { x -> x * 2L })
    println(la.loadAt(0))
}
