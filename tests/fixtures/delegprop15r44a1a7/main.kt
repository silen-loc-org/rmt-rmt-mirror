import kotlin.reflect.KProperty

// A user delegate whose accessors do not take (Any?, KProperty<*>) and the property's own type: a primitive
// getValue for an Any property (boxed), a Number setValue for an Int property (boxed and cast), a specific
// thisRef type, a generic getValue, and the same shapes in an object, a companion and a local.

class Plain {
    operator fun getValue(thisRef: Any?, p: KProperty<*>): Int = 42
    operator fun setValue(thisRef: Any?, p: KProperty<*>, v: Any?) { println("set " + v) }
}

class NumberSetter {
    operator fun getValue(thisRef: Any?, p: KProperty<*>): Int = 7
    operator fun setValue(thisRef: Any?, p: KProperty<*>, v: Number) { println("number " + v) }
}

class Nullable {
    operator fun getValue(thisRef: Any?, p: KProperty<*>): Int = 8
    operator fun setValue(thisRef: Any?, p: KProperty<*>, v: Any?) { println("nullable " + v) }
}

class Named {
    operator fun getValue(thisRef: Holder, p: KProperty<*>): String = "n:" + p.name + ":" + thisRef.tag
    operator fun setValue(thisRef: Holder, p: KProperty<*>, v: String) { println("set " + v + " " + thisRef.tag) }
}

class Generic {
    operator fun <T> getValue(thisRef: Any?, p: KProperty<*>): T = "gen" as T
    operator fun <T> setValue(thisRef: Any?, p: KProperty<*>, v: T) { println("generic " + v) }
}

class ObjectNamed {
    operator fun getValue(thisRef: Solo, p: KProperty<*>): String = "o:" + p.name + ":" + thisRef.tag
    operator fun setValue(thisRef: Solo, p: KProperty<*>, v: String) { println("solo " + v + " " + thisRef.tag) }
}

class CompanionNamed {
    operator fun getValue(thisRef: Shared.Companion, p: KProperty<*>): String = "c:" + p.name
    operator fun setValue(thisRef: Shared.Companion, p: KProperty<*>, v: String) { println("companion " + v) }
}

class Holder(val tag: String) {
    var any: Any by Plain()
    var n: Int by NumberSetter()
    var nullable: Int? by Nullable()
    val q: String by Named()
    var r: String by Named()
    val g: String by Generic()
}

class Shared {
    companion object {
        val cq: String by CompanionNamed()
        var cr: String by CompanionNamed()
    }
}

object Solo {
    val tag = "s"
    val oq: String by ObjectNamed()
    var orr: String by ObjectNamed()
}

fun main() {
    val h = Holder("t")
    println(h.any)
    h.any = "x"
    println(h.any)
    println(h.n)
    h.n = 5
    println(h.nullable)
    h.nullable = 6
    println(h.q)
    h.r = "v"
    println(h.r)
    println(h.g)
    println(Shared.cq)
    Shared.cr = "w"
    println(Solo.oq)
    Solo.orr = "y"
    println(Solo.orr)

    val local: Any by Plain()
    println(local)
    var localAny: Any by Plain()
    println(localAny)
    localAny = "z"
    val localGeneric: String by Generic()
    println(localGeneric)
}
