// Captured vars in lambdas passed to a user inline function with a noinline parameter: ++, =, += on Long and String,
// and a var that a non-inline lambda also captures (row 15u35h).
inline fun withLog(tag: String, noinline describe: () -> String, action: () -> Unit) {
    println("begin $tag")
    action()
    println("end $tag: ${describe()}")
}

inline fun twice(action: () -> Unit) {
    action()
    action()
}

fun main() {
    var counter = 0
    withLog("inc", { "count=$counter" }) {
        counter++
    }
    println(counter)
    withLog("set", { "count=$counter" }) {
        counter = 9
    }
    println(counter)
    var total = 0L
    withLog("long", { "total=$total" }) {
        total += 4L
    }
    println(total)
    var label = "a"
    withLog("str", { "label=$label" }) {
        label += "b"
    }
    println(label)
    var shared = 0
    val bump = { shared += 10 }
    withLog("shared", { "shared=$shared" }) {
        shared += 4
    }
    bump()
    println(shared)
    var n = 0
    twice {
        withLog("nested", { "n=$n" }) {
            n += 2
        }
    }
    println(n)
}
