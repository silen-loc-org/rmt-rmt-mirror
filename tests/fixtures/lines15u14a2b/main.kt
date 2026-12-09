fun main() { val fs = mutableListOf<() -> Int>(); for (i in 1..3) fs.add { i * 10 }; println(fs.map { it() }) }
fun plain() { val ns = mutableListOf<Int>(); for (i in 1..3) ns.add(i); println(ns) }
