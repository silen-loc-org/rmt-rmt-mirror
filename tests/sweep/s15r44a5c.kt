// Companion properties with a custom setter (`field` through the outer class's accessors), a `private set`
// (no setter method; stores through `access$setX$cp`), a custom getter with an initializer, a private
// custom getter, a private `var` with a custom getter, and a `var` with type arguments.
class Outer {
    companion object {
        var scale: Int = 1
            set(value) {
                field = value * 2
            }
        var total = 0
            private set
        val base = 1
            get() = field + 1
        private val fixed: Int
            get() = 7
        var label: String = "a"
            set(value) {
                field = value.uppercase()
            }
        private var hidden = 3
            get() = field + 100
        var items: List<String> = emptyList()
            private set

        fun step(): Int {
            scale = 5
            scale += 1
            total = 2
            total++
            total += 3
            items = listOf("x")
            return total + base + fixed + hidden
        }
    }

    fun write(): Int {
        Companion.scale = 9
        Companion.scale += 1
        return Companion.scale + Companion.base
    }
}

fun main() {
    println(Outer.scale)
    Outer.scale = 4
    println(Outer.scale)
    println(Outer.base)
    println(Outer.step())
    println(Outer.scale)
    println(Outer().write())
    Outer.label = "hello"
    println(Outer.label)
    println(Outer.total)
    println(Outer.items)
}
