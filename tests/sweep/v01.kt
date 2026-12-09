open class Base(val x: Int) { open val desc get() = "base $x"; override fun toString() = desc }
class Derived(x: Int, val y: Int) : Base(x) { override val desc get() = "derived $x $y" }
fun main() { val b: Base = Derived(1, 2); println(b); println(Base(3)) }
