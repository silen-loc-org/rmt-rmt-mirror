// Initialization order: init blocks, property initializers, secondary constructors, and open-member calls from a base constructor.
open class Base(val label: String) {
    protected open val kind: String = "base"
    val created: String

    init {
        created = "$label/${describe()}"
        println("Base init $label")
    }

    open fun describe(): String = "base:$kind"
}

open class Derived(label: String, private val weight: Int) : Base(label) {
    override val kind: String = "derived"
    private var notes = mutableListOf<String>()

    init {
        notes.add("init weight=$weight")
        println("Derived init $weight")
    }

    constructor(label: String) : this(label, 1) {
        notes.add("secondary")
    }

    override fun describe(): String = "derived(${super.describe()}, w=$weight)"

    fun notesText(): String = notes.joinToString("|")
}

class Leaf(name: String) : Derived(name, 5) {
    val tag = name.uppercase()

    override fun describe(): String = "leaf[" + super.describe() + "]"
}

abstract class Shape(val sides: Int) {
    init {
        println("Shape with $sides sides")
    }

    abstract val label: String
}

class Triangle : Shape(3) {
    override val label = "tri"
}

fun main() {
    val d = Derived("alpha", 3)
    println(d.created)
    println(d.describe())
    println(d.notesText())
    val s = Derived("beta")
    println(s.created)
    println(s.notesText())
    val l = Leaf("gamma")
    println(l.created)
    println(l.tag)
    println(l.describe())
    val t = Triangle()
    println(t.label + " " + t.sides)
    val b: Base = l
    println(b.label + " " + (b is Derived))
}
