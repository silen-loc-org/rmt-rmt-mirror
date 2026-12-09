class Box<T> { private val items = ArrayList<T>(); fun add(x: T) { items.add(x) }; fun take(): T = items.removeAt(items.size - 1); val count get() = items.size }
class Pair2(val a: Int) { val twice get() = a * 2; fun inc() = a + 1; constructor(): this(5) }
fun main() { val b = Box<Int>(); b.add(1); b.add(2); println(b.take()); println(b.count); val p = Pair2(); println(p.twice); println(p.inc()) }
