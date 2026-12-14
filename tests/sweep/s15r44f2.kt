class Slot2<T>(var value: T)

fun erased() {
    val d = Slot2(0.1)
    println(d.value * 4)
    val l = Slot2(5L)
    println(l.value + 1)
    val i = Slot2(10)
    println(i.value + 1L)
    println(i.value < 3L)
    println(i.value.compareTo(3L))
    println(-d.value)
    println(i.value.toLong() + 1)
    val n = 7L
    val x = 2.0
    println(i.value * x)
    println(i.value + n)
    println(i.value < n)
    println(i.value.compareTo(n))
    println(l.value < 3)
    println(l.value.compareTo(2))
    println(d.value < 3)
    println(i.value < 3L)
    val f = Slot2(1.5f)
    println(f.value * 2)
    println(i.value.compareTo(2.0))
    println(l.value - d.value)
    println(i.value / 4L)
    println(i.value % 4L)
}

fun platform() {
    val p = java.lang.Integer.getInteger("nope")
    println(p + 1L)
    val q = java.lang.Long.getLong("nope")
    println(q * 2)
    println(-p)
    println(p.compareTo(2L))
}

fun main() {
    erased()
    platform()
}
