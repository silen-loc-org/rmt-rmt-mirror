import kotlin.concurrent.atomics.AtomicArray
import kotlin.concurrent.atomics.AtomicIntArray
import kotlin.concurrent.atomics.AtomicLongArray
import kotlin.concurrent.atomics.ExperimentalAtomicApi

@OptIn(ExperimentalAtomicApi::class)
fun main() {
    val ia = AtomicIntArray(3) { it * 2 }
    println(ia.size)
    println(ia.loadAt(0) + ia.loadAt(1) + ia.loadAt(2))
    val la = AtomicLongArray(2) { it.toLong() + 7L }
    println(la.size)
    println(la.loadAt(0) + la.loadAt(1))
    val aa = AtomicArray<String>(2) { "s$it" }
    println(aa.size)
    println(aa.loadAt(0) + aa.loadAt(1))
    val empty = AtomicIntArray(0) { 1 }
    println(empty.size)
}
