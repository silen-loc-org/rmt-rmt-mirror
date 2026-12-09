// A property delegated to a user class, and to a map, inside an `object`: its delegate is a static field,
// built in `<clinit>` after the instance (row 15r44a1a5).
import kotlin.reflect.KProperty

class Counter {
    private var calls = 0
    operator fun getValue(thisRef: Any?, property: KProperty<*>): Int {
        calls++
        return calls * 10
    }
    operator fun setValue(thisRef: Any?, property: KProperty<*>, value: Int) {
        calls = value
    }
}

class Upper(private var stored: String) {
    operator fun getValue(thisRef: Any?, property: KProperty<*>): String = stored.uppercase()
    operator fun setValue(thisRef: Any?, property: KProperty<*>, newValue: String) {
        stored = newValue
    }
}

object Obj {
    var x: Int by Counter()
    val a: Int by mapOf("a" to 5)
    var s: String by Upper("first")
    val tag = "t"
}

fun main() {
    println(Obj.x)
    Obj.x = 7
    println(Obj.x)
    println(Obj.a)
    println(Obj.s)
    Obj.s = "second"
    println(Obj.s + Obj.tag)
}
