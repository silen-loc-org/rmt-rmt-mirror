import java.util.ArrayList
import java.util.HashMap
import java.util.HashSet
import java.util.LinkedHashMap
import java.util.TreeMap
import java.util.Vector
import java.util.concurrent.ConcurrentHashMap

fun hashCompute(): String {
    val m = HashMap<String, String>()
    return m.computeIfAbsent("k") { k -> k + "x" }
}

fun cmMerge(): String? {
    val m = ConcurrentHashMap<String, String>()
    return m.merge("k", "v") { a, b -> a + b }
}

fun cmCompute(): String? {
    val m = ConcurrentHashMap<String, String>()
    return m.compute("k") { k, v -> k + v }
}

fun cmForEach() {
    val m = ConcurrentHashMap<String, String>()
    m.forEach { k, v -> println(k + v) }
}

fun treeCompute(): String {
    val m = TreeMap<String, String>()
    return m.computeIfAbsent("k") { k -> k + "x" }
}

fun linkedCompute(): String {
    val m = LinkedHashMap<String, String>()
    return m.computeIfAbsent("k") { k -> k + "x" }
}

fun hashForEach() {
    val m = HashMap<String, String>()
    m.forEach { k, v -> println(k + v) }
}

fun listRemove(): Boolean {
    val l = ArrayList<String>()
    l.add("a")
    return l.removeIf { it.length > 1 }
}

fun vectorRemove(): Boolean {
    val v = Vector<String>()
    v.add("a")
    return v.removeIf { it.length > 1 }
}

fun setRemove(): Boolean {
    val s = HashSet<String>()
    s.add("a")
    return s.removeIf { it.length > 1 }
}

fun keySetRemove(): Boolean {
    val s = ConcurrentHashMap.newKeySet<String>()
    s.add("a")
    return s.removeIf { it.length > 1 }
}

fun listForEach() {
    val l = ArrayList<String>()
    l.add("a")
    l.forEach { println(it.length) }
}

fun main() {
    println(hashCompute())
    println(cmMerge())
    println(cmCompute())
    cmForEach()
    println(treeCompute())
    println(linkedCompute())
    hashForEach()
    println(listRemove())
    println(vectorRemove())
    println(setRemove())
    println(keySetRemove())
    listForEach()
}
