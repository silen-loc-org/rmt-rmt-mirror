import java.util.concurrent.ConcurrentHashMap

fun ai(n: Int) = Integer.valueOf(n)

fun getPrint(n: Int) {
    val m = ConcurrentHashMap<String, Int>()
    m.put("k", n)
    println(m.get("k"))
}

fun mergePrint(n: Int) {
    val m = ConcurrentHashMap<String, Int>()
    m.put("k", n)
    println(m.merge("k", 1) { a, b -> a + b })
}

fun mergeLocal(n: Int) {
    val m = ConcurrentHashMap<String, Int>()
    m.put("k", n)
    val r = m.merge("k", 1) { a, b -> a + b }
    println(r)
}

fun mergeBang(n: Int) {
    val m = ConcurrentHashMap<String, Int>()
    m.put("k", n)
    println(m.merge("k", 1) { a, b -> a + b }!!)
}

fun mergeTemplate(n: Int) {
    val m = ConcurrentHashMap<String, Int>()
    m.put("k", n)
    println("${m.merge("k", 1) { a, b -> a + b }}")
}

fun getOrDefaultPrint(n: Int) {
    val m = ConcurrentHashMap<String, Int>()
    m.put("k", n)
    println(m.getOrDefault("k", 0))
}

fun getOrDefaultTemplate(n: Int) {
    val m = ConcurrentHashMap<String, Int>()
    m.put("k", n)
    println("${m.getOrDefault("k", 0)}")
}

fun getTemplate(n: Int) {
    val m = ConcurrentHashMap<String, Int>()
    m.put("k", n)
    println("${m.get("k")}")
}

fun listGetPrint(n: Int) {
    val l = java.util.ArrayList<Int>()
    l.add(n)
    println(l.get(0))
}

fun listGetMax(n: Int) {
    val l = java.util.ArrayList<Int>()
    l.add(n)
    println(maxOf(l.get(0), 3))
}

fun listGetTemplate(n: Int) {
    val l = java.util.ArrayList<Int>()
    l.add(n)
    println("${l.get(0)}")
}

fun listGetAliased(n: Int) {
    val l = ArrayList<Int>()
    l.add(n)
    println(l.get(0))
}

fun valueOfPrint(n: Int) {
    println(Integer.valueOf(n))
}

fun kotlinPrint(n: Int) {
    println(ai(n))
}

fun kotlinPlus(n: Int) {
    println(ai(n) + 1)
}

fun kotlinTemplate(n: Int) {
    println("${ai(n)}")
}

fun main() {
    getPrint(1)
    mergePrint(2)
    mergeLocal(3)
    mergeBang(4)
    mergeTemplate(5)
    getOrDefaultPrint(6)
    getOrDefaultTemplate(7)
    getTemplate(8)
    listGetPrint(9)
    listGetMax(10)
    listGetTemplate(11)
    listGetAliased(13)
    valueOfPrint(14)
    kotlinPrint(15)
    kotlinPlus(16)
    kotlinTemplate(17)
}
