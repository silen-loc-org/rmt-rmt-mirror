import kotlin.concurrent.atomics.AtomicBoolean
import kotlin.concurrent.atomics.AtomicInt
import kotlin.concurrent.atomics.AtomicLong
import kotlin.concurrent.atomics.AtomicReference
import kotlin.concurrent.atomics.ExperimentalAtomicApi
import kotlin.concurrent.atomics.fetchAndIncrement
import kotlin.concurrent.atomics.incrementAndFetch
import kotlin.concurrent.atomics.plusAssign
import kotlin.concurrent.atomics.update

@OptIn(ExperimentalAtomicApi::class)
fun counter(start: Int): AtomicInt = AtomicInt(start)

@OptIn(ExperimentalAtomicApi::class)
fun main() {
    val a = AtomicInt(4)
    a.store(7)
    println(a.load())
    println(a.exchange(9))
    println(a.compareAndSet(9, 10))
    println(a.compareAndExchange(10, 11))
    println(a.fetchAndAdd(2))
    println(a.addAndFetch(3))
    println(a.load())
    val c = counter(1)
    c += 5
    println(c.fetchAndIncrement())
    println(c.incrementAndFetch())
    c.update { it * 2 }
    println(c.incrementAndFetch())
    println(c.load())
    println(a)
    val l = AtomicLong(5L)
    l.store(8L)
    println(l.fetchAndAdd(10L))
    println(l.load())
    val b = AtomicBoolean(false)
    println(b.compareAndSet(false, true))
    println(b.load())
    println(b.exchange(false))
    val r = AtomicReference("x")
    r.store("y")
    println(r.load())
    println(r.exchange("z"))
    println(r)
}
