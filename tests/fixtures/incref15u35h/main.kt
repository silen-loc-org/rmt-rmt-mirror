inline fun withLog(tag: String, noinline describe: () -> String, action: () -> Unit) {
    println("begin $tag")
    action()
    println("end $tag: ${describe()}")
}

fun incInt() {
    var counter = 0
    withLog("inc", { "count=$counter" }) {
        counter++
    }
    println(counter)
}

fun assignInt() {
    var counter = 0
    withLog("set", { "count=$counter" }) {
        counter = 9
    }
    println(counter)
}

fun addLong() {
    var total = 0L
    withLog("long", { "total=$total" }) {
        total += 4L
    }
    println(total)
}

fun addString() {
    var label = "a"
    withLog("str", { "label=$label" }) {
        label += "b"
    }
    println(label)
}

fun sharedWithLambda() {
    var counter = 0
    val bump = { counter += 10 }
    withLog("shared", { "count=$counter" }) {
        counter += 4
    }
    bump()
    println(counter)
}

fun main() {
    incInt()
    assignInt()
    addLong()
    addString()
    sharedWithLambda()
}
