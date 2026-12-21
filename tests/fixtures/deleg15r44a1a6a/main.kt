// A user-delegated property that is internal, protected or override (row 15r44a1a6a).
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

class C {
    internal var y: Int by Counter()
    internal val z: Int by Counter()
    internal val tag: String by Tag("c-")
    fun bump(): Int {
        y = y + 1
        return y + z
    }
}

open class B {
    protected val p: String by Tag("p-")
    protected var q: Int by Counter()
    fun show(): String = p + q
    fun putQ(v: Int) {
        q = v
    }
}

class D : B() {
    fun other(): String = p + q
    fun assign(): Int {
        q = q + 2
        return q
    }
}

interface I {
    val v: Int
    var w: Int
}

class E : I {
    override val v: Int by Counter()
    override var w: Int by Counter()
    fun bump(): Int {
        w = w + 1
        return v + w
    }
}

fun main() {
    val c = C()
    println(c.bump())
    c.y = 5
    println(c.y)
    println(c.z)
    println(c.tag)
    println(B().show())
    val d = D()
    println(d.other())
    println(d.assign())
    d.putQ(7)
    println(d.show())
    val e = E()
    println(e.bump())
    val i: I = e
    println(i.v)
    i.w = 9
    println(i.w)
}
