import kotlin.reflect.KProperty

// Top-level delegates `by` a top-level interface-typed property (row 15r44a1a7a2a): reads and writes from `main`, a
// function, and a lambda; a `val` by an interface; a `var` by a property of an abstract class type.
interface Rule {
    operator fun getValue(thisRef: Any?, p: KProperty<*>): Int
    operator fun setValue(thisRef: Any?, p: KProperty<*>, v: Int)
}

class Counter : Rule {
    var reads = 0
    var last = 0
    override operator fun getValue(thisRef: Any?, p: KProperty<*>): Int {
        reads++
        return last
    }
    override operator fun setValue(thisRef: Any?, p: KProperty<*>, v: Int) {
        last = v * 2
    }
}

class Const : Rule {
    override operator fun getValue(thisRef: Any?, p: KProperty<*>): Int = 11
    override operator fun setValue(thisRef: Any?, p: KProperty<*>, v: Int) {}
}

abstract class Holder {
    abstract operator fun getValue(thisRef: Any?, p: KProperty<*>): String
}

class Name : Holder() {
    override operator fun getValue(thisRef: Any?, p: KProperty<*>): String = "name:" + p.name
}

val counter: Rule = Counter()
var total: Int by counter
val const: Rule = Const()
val fixedValue: Int by const
val holder: Holder = Name()
val label: String by holder

fun bump(by: Int): Int {
    total = total + by
    return total
}

fun main() {
    println(total)
    total = 5
    println(total)
    println(bump(3))
    println(fixedValue)
    println(label)
    val read = { total }
    println(read())
    println((counter as Counter).reads)
}
