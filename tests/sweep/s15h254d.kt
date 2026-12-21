import kotlin.reflect.KProperty

class Registry {
    inner class Slot<T>(private val default: T) {
        operator fun getValue(thisRef: Registry, prop: KProperty<*>): T = default

        fun read(): T = default
    }

    fun <T> slot(default: T) = Slot(default)

    val size by slot(0)
    val name by slot("x")
}

class Store {
    inner class Cell<T>(private var v: T) {
        operator fun getValue(thisRef: Store, prop: KProperty<*>): T = v

        operator fun setValue(thisRef: Store, prop: KProperty<*>, value: T) {
            v = value
        }
    }

    fun <T> cell(init: T) = Cell(init)

    var count by cell(1)
}

fun main() {
    val r = Registry()
    println(r.size + 1)
    println(r.name + "y")
    val s = r.slot(5)
    println(s.read() + 2)
    val p: KProperty<*> = Registry::size
    println(s.getValue(r, p) + 3)
    val st = Store()
    st.count += 4
    println(st.count * 2)
}
