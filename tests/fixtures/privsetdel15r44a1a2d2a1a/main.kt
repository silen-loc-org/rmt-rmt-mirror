import kotlin.properties.Delegates

// A `private set` on a member `var` with a delegate: kotlinc writes its setter `private final`, and its metadata
// setter flags carry the private visibility (row 15r44a1a2d2a1a; probes `v4`, `v11`, `v20`, `v21`).

class Notnull {
    var n: Int by Delegates.notNull()
        private set

    init {
        n = 3
    }

    fun bump() {
        n = n + 1
    }
}

class Observed {
    var n: Int by Delegates.observable(0) { _, old, new -> println("$old -> $new") }
        private set

    fun bump() {
        n = n + 1
    }
}

class Plain {
    private var stored = 0
    operator fun getValue(thisRef: Any?, property: Any?): Int = stored
    operator fun setValue(thisRef: Any?, property: Any?, value: Int) {
        stored = value
    }
}

class UserDelegated {
    var n: Int by Plain()
        private set

    fun bump() {
        n = n + 1
    }
}

class MapBacked {
    private val m = mutableMapOf<String, Any?>("n" to 0)

    var n: Int by m
        private set

    fun bump() {
        n = n + 1
    }
}

fun main() {
    val a = Notnull()
    a.bump()
    println(a.n)
    val b = Observed()
    b.bump()
    println(b.n)
    val c = UserDelegated()
    c.bump()
    println(c.n)
    val d = MapBacked()
    d.bump()
    println(d.n)
}
