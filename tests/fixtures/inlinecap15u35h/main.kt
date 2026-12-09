inline fun withLog(tag: String, noinline describe: () -> String, action: () -> Unit) {
    println("begin $tag")
    action()
    println("end $tag: ${describe()}")
}

fun main() {
    var counter = 0
    withLog("sum", { "count=$counter" }) {
        counter += 4
    }
    println(counter)
}
