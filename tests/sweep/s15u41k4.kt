// Catch bodies that declare a local: the local's scope ends before the body's last value is popped or stored
// (row 15u41k4), in a statement try, a value try, a try that returns, and a try that throws.
class CatchError(val id: Int) : RuntimeException("caught $id")

fun statementPop(list: MutableList<String>): Int {
    var n = 0
    try {
        n = list.size
    } catch (e: Exception) {
        val err = CatchError(1)
        list.add("err ${err.id}")
    }
    return n
}

fun valueStore(list: MutableList<String>): Int {
    val r = try {
        list.size
    } catch (e: Exception) {
        val err = CatchError(2)
        err.id + list.size
    }
    return r
}

fun returns(list: MutableList<String>): Int {
    try {
        list.size
    } catch (e: Exception) {
        val err = CatchError(3)
        return err.id
    }
    return 0
}

fun throws(list: MutableList<String>) {
    try {
        list.size
    } catch (e: Exception) {
        val err = CatchError(4)
        throw err
    }
}

fun main() {
    val list = mutableListOf("a")
    try {
        throw IllegalStateException("boom")
    } catch (e: Exception) {
        val err = CatchError(5)
        list.add("caught ${err.id}")
    }
    println(statementPop(list))
    println(valueStore(list))
    println(returns(list))
    try {
        throws(list)
    } catch (e: CatchError) {
        println(e.message)
    }
    println(list)
}
