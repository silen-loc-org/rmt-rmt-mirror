import kotlin.reflect.KProperty

// Top-level user delegates whose `by` is a top-level property of an interface type (row 15r44a1a7a2a): a `var` and a
// `val` by a property typed `Rule`, a private `var`, a `var` by a function returning `Rule`, a `var` by a constructor call
// `as Rule`, and a `var` by a property of an abstract class type (a class call, `invokevirtual`).
interface Rule {
    operator fun getValue(thisRef: Any?, p: KProperty<*>): Int
    operator fun setValue(thisRef: Any?, p: KProperty<*>, v: Int)
}

class Store : Rule {
    var stored: Int = 0
    override operator fun getValue(thisRef: Any?, p: KProperty<*>): Int = stored
    override operator fun setValue(thisRef: Any?, p: KProperty<*>, v: Int) {
        stored = v
    }
}

class Fixed : Rule {
    override operator fun getValue(thisRef: Any?, p: KProperty<*>): Int = 7
    override operator fun setValue(thisRef: Any?, p: KProperty<*>, v: Int) {}
}

abstract class Base {
    abstract operator fun getValue(thisRef: Any?, p: KProperty<*>): Int
    abstract operator fun setValue(thisRef: Any?, p: KProperty<*>, v: Int)
}

class Impl : Base() {
    var kept: Int = 0
    override operator fun getValue(thisRef: Any?, p: KProperty<*>): Int = kept
    override operator fun setValue(thisRef: Any?, p: KProperty<*>, v: Int) {
        kept = v + 1
    }
}

val st: Rule = Store()
var top: Int by st
val fx: Rule = Fixed()
val fixed: Int by fx
private val pr: Rule = Store()
private var secret: Int by pr
val base: Base = Impl()
var based: Int by base

fun mk(): Rule = Store()

var viaFun: Int by mk()
var viaCast: Int by Store() as Rule

fun bump(): Int {
    secret = secret + 1
    return secret
}

fun main() {
    println(top)
    top = 5
    println(top)
    println(fixed)
    println(bump())
    println(bump())
    based = 4
    println(based)
    viaFun = 2
    println(viaFun)
    viaCast = 3
    println(viaCast)
}
