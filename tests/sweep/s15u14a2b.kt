fun main() { val ns = mutableListOf<Int>(); for (i in 1..3) ns.add(i); println(ns); val fs = mutableListOf<() -> Int>(); for (i in 1..2) fs.add { i + 1 }; println(fs.map { it() }) }
