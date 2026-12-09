import kotlin.concurrent.atomics.AtomicInt
import kotlin.concurrent.atomics.ExperimentalAtomicApi
@OptIn(ExperimentalAtomicApi::class)
fun main() {
    val a = AtomicInt(4)
    a.store(7)
    println(a.load())
    println(a.fetchAndAdd(2))
    println(a.load())
}
