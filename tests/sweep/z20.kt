// open val read in the superclass constructor (before the subclass field is set), open val overridden with a getter,
// a subclass constructor parameter that overrides an open val.
open class Widget(val name: String) {
    open val size: Int = 10
    open val label: String get() = "w:$name"
    val computed: Int

    init {
        computed = size * 2
        println("init Widget size=$size computed=$computed")
    }
}

class Big : Widget("big") {
    override val size: Int = 50
    override val label: String get() = "B:" + super.label
}

open class Chain(open val depth: Long = 3L) {
    val doubled: Long = depth * 2

    init {
        println("Chain depth=$depth doubled=$doubled")
    }
}

class Deep(override val depth: Long) : Chain()

fun main() {
    val w = Widget("small")
    println(w.computed)
    val b = Big()
    println(b.computed)
    println(b.size + b.computed)
    println(b.label)
    val d = Deep(7L)
    println(d.doubled)
    println(d.depth)
    val asBase: Widget = b
    println(asBase.size)
}
