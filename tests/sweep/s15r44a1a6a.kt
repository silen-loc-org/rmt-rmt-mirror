// User-delegated internal, protected and override properties (row 15r44a1a6a): an internal `var` and `val` of a class,
// of an object and of a companion, a protected `val` and `var` read by a subclass, and an override of an interface's `val` and `var`.
import kotlin.reflect.KProperty

class Counter {
    var calls = 0
    operator fun getValue(thisRef: Any?, property: KProperty<*>): Int {
        calls++
        return calls * 10
    }
    operator fun setValue(thisRef: Any?, property: KProperty<*>, value: Int) {
        calls = value
    }
}

class Tag(private val label: String) {
    operator fun getValue(thisRef: Any?, property: KProperty<*>): String = label + property.name
}

class Holder {
    internal var y: Int by Counter()
    internal val tag: String by Tag("h-")
    companion object {
        internal var n: Int by Counter()
    }
    fun bump(): Int {
        y = y + 1
        n = n + 2
        return y + n
    }
}

object Obj {
    internal val k: Int by Counter()
}

open class Base {
    protected val p: String by Tag("p-")
    protected var q: Int by Counter()
    fun show(): String = p + q
}

class Sub : Base() {
    fun other(): String = p + q
    fun assign(): Int {
        q = q + 2
        return q
    }
}

interface Shape {
    val v: Int
    var w: Int
}

class Round : Shape {
    override val v: Int by Counter()
    override var w: Int by Counter()
    fun bump(): Int {
        w = w + 1
        return v + w
    }
}

fun main() {
    val h = Holder()
    println(h.bump())
    h.y = 5
    println(h.y)
    println(h.tag)
    println(Obj.k)
    println(Base().show())
    val s = Sub()
    println(s.other())
    println(s.assign())
    println(s.show())
    val r = Round()
    println(r.bump())
    val sh: Shape = r
    println(sh.v)
    sh.w = 9
    println(sh.w)
}
